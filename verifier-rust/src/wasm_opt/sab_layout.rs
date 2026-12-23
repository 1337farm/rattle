// Copyright (c) 2026 Daniel White (1337farm) (layered on top of Anthropic PBC Rattle)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

//! Canonical `RSAB` v1 SharedArrayBuffer / linear-memory layout descriptor (`rattle_sab_layout`).
//!
//! Wire format (little-endian, 4-byte aligned):
//! - Header (8 bytes): magic `"RSAB"`, `version: u16 = 1`, `entry_count: u16`
//! - Entries (16 bytes each):
//!   `(id: u32, byte_offset: u32, len: u32, elem_type: u8, flags: u8, reserved: u16)`
//! - Embedded as WASM custom section `"rattle_sab_layout"` (preserved when `strip_custom = true`).

use super::codec::{read_uleb32, write_uleb32};
use std::collections::HashSet;

pub const SAB_SECTION_NAME: &str = "rattle_sab_layout";
pub const RSAB_MAGIC: &[u8; 4] = b"RSAB";
pub const RSAB_VERSION: u16 = 1;
pub const SAB_FLAG_ALIAS: u8 = 0x01;
pub const SAB_FLAG_ATOMIC: u8 = 0x02;
pub const SAB_FLAGS_KNOWN_MASK: u8 = SAB_FLAG_ALIAS | SAB_FLAG_ATOMIC;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SabElemType {
    U8 = 0,
    I8 = 1,
    U16 = 2,
    I16 = 3,
    U32 = 4,
    I32 = 5,
    F32 = 6,
    F64 = 7,
}

impl SabElemType {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "u8" => Ok(Self::U8),
            "i8" => Ok(Self::I8),
            "u16" => Ok(Self::U16),
            "i16" => Ok(Self::I16),
            "u32" => Ok(Self::U32),
            "i32" => Ok(Self::I32),
            "f32" => Ok(Self::F32),
            "f64" => Ok(Self::F64),
            other => Err(format!("unknown elem_type '{other}'")),
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, String> {
        match tag {
            0 => Ok(Self::U8),
            1 => Ok(Self::I8),
            2 => Ok(Self::U16),
            3 => Ok(Self::I16),
            4 => Ok(Self::U32),
            5 => Ok(Self::I32),
            6 => Ok(Self::F32),
            7 => Ok(Self::F64),
            other => Err(format!("unknown RSAB elem_type tag {other}")),
        }
    }

    pub fn byte_size(self) -> u32 {
        match self {
            Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SabSlotDecl {
    pub id: u32,
    pub elem_type: SabElemType,
    pub len: u32,
    pub flags: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabEntry {
    pub id: u32,
    pub byte_offset: u32,
    pub len: u32,
    pub elem_type: SabElemType,
    pub flags: u8,
    pub reserved: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SabDescriptor {
    pub version: u16,
    pub total_bytes: u32,
    pub padding_bytes: u32,
    pub entries: Vec<SabEntry>,
}

/// Parse a line-oriented slot manifest:
/// `<id> <name> <u8|i8|u16|i16|u32|i32|f32|f64> <len> [atomic|alias ...]`
pub fn parse_manifest(text: &str) -> Result<Vec<SabSlotDecl>, String> {
    let mut out = Vec::new();
    for (line_idx, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            return Err(format!(
                "manifest line {}: expected '<id> <name> <type> <len> [flags...]'",
                line_idx + 1
            ));
        }
        let id: u32 = parts[0]
            .parse()
            .map_err(|_| format!("manifest line {}: invalid id '{}'", line_idx + 1, parts[0]))?;
        let elem_type = SabElemType::parse(parts[2])
            .map_err(|e| format!("manifest line {}: {e}", line_idx + 1))?;
        let len: u32 = parts[3]
            .parse()
            .map_err(|_| format!("manifest line {}: invalid len '{}'", line_idx + 1, parts[3]))?;
        if len == 0 {
            return Err(format!("manifest line {}: len must be >= 1", line_idx + 1));
        }
        let mut flags = 0u8;
        for &tok in &parts[4..] {
            match tok {
                "alias" => flags |= SAB_FLAG_ALIAS,
                "atomic" => flags |= SAB_FLAG_ATOMIC,
                other => {
                    return Err(format!(
                        "manifest line {}: unknown flag '{other}'",
                        line_idx + 1
                    ))
                }
            }
        }
        out.push(SabSlotDecl {
            id,
            elem_type,
            len,
            flags,
        });
    }
    Ok(out)
}

/// Deterministically pack slots with natural alignment (largest alignment first) into `RSAB` v1.
pub fn pack_slots(decls: &[SabSlotDecl]) -> Result<SabDescriptor, String> {
    if decls.len() > u16::MAX as usize {
        return Err("RSAB v1 supports at most 65535 entries".into());
    }
    let mut ids = HashSet::new();
    let mut ordered: Vec<(u32, u32, &SabSlotDecl)> = Vec::with_capacity(decls.len());

    for d in decls {
        if !ids.insert(d.id) {
            return Err(format!("duplicate RSAB slot id {}", d.id));
        }
        let align = d.elem_type.byte_size();
        let bytes = d
            .len
            .checked_mul(align)
            .ok_or_else(|| format!("slot id {} byte size overflow", d.id))?;
        ordered.push((align, bytes, d));
    }

    ordered.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.id.cmp(&b.2.id))
    });

    let mut cursor = 0u32;
    let mut padding = 0u32;
    let mut max_align = 4u32;
    let mut entries = Vec::with_capacity(ordered.len());

    for (align, bytes, d) in ordered {
        max_align = max_align.max(align);
        let rem = cursor % align;
        let pad = if rem == 0 { 0 } else { align - rem };
        cursor = cursor
            .checked_add(pad)
            .ok_or_else(|| "RSAB packed offset overflow".to_string())?;
        padding = padding
            .checked_add(pad)
            .ok_or_else(|| "RSAB padding overflow".to_string())?;
        let byte_offset = cursor;
        cursor = cursor
            .checked_add(bytes)
            .ok_or_else(|| "RSAB total size overflow".to_string())?;
        entries.push(SabEntry {
            id: d.id,
            byte_offset,
            len: d.len,
            elem_type: d.elem_type,
            flags: d.flags,
            reserved: 0,
        });
    }

    let tail_rem = cursor % max_align;
    let tail_pad = if tail_rem == 0 { 0 } else { max_align - tail_rem };
    cursor = cursor
        .checked_add(tail_pad)
        .ok_or_else(|| "RSAB aligned tail overflow".to_string())?;
    padding = padding
        .checked_add(tail_pad)
        .ok_or_else(|| "RSAB padding overflow".to_string())?;

    entries.sort_by_key(|e| e.byte_offset);
    let desc = SabDescriptor {
        version: RSAB_VERSION,
        total_bytes: cursor,
        padding_bytes: padding,
        entries,
    };
    validate_entries(&desc.entries, Some(desc.total_bytes))?;
    Ok(desc)
}

/// Validate uniqueness, flags/reserved, alignment, `max_bytes`, and non-overlap (respecting `SAB_FLAG_ALIAS = 0x01`).
pub fn validate_entries(entries: &[SabEntry], max_bytes: Option<u32>) -> Result<(), String> {
    let mut seen_ids = HashSet::with_capacity(entries.len());
    let mut ranges: Vec<(u32, u32, u32)> = Vec::new();
    for e in entries {
        if !seen_ids.insert(e.id) {
            return Err(format!("duplicate RSAB slot id {}", e.id));
        }
        if e.len == 0 {
            return Err(format!("RSAB slot {} len must be >= 1", e.id));
        }
        if (e.flags & !SAB_FLAGS_KNOWN_MASK) != 0 {
            return Err(format!(
                "RSAB slot {} has unknown flag bits 0x{:02x}",
                e.id,
                e.flags & !SAB_FLAGS_KNOWN_MASK
            ));
        }
        if e.reserved != 0 {
            return Err(format!(
                "RSAB slot {} has non-zero reserved field {}",
                e.id, e.reserved
            ));
        }
        let align = e.elem_type.byte_size();
        if e.byte_offset % align != 0 {
            return Err(format!(
                "RSAB slot {} offset {} misaligned for {}-byte elem",
                e.id, e.byte_offset, align
            ));
        }
        let byte_len = e
            .len
            .checked_mul(align)
            .ok_or_else(|| format!("RSAB slot {} size overflow", e.id))?;
        let end = e
            .byte_offset
            .checked_add(byte_len)
            .ok_or_else(|| format!("RSAB slot {} end overflow", e.id))?;
        if let Some(limit) = max_bytes {
            if end > limit {
                return Err(format!(
                    "RSAB slot {} end {} exceeds max_bytes {}",
                    e.id, end, limit
                ));
            }
        }
        if (e.flags & SAB_FLAG_ALIAS) == 0 {
            ranges.push((e.byte_offset, end, e.id));
        }
    }
    ranges.sort_by_key(|r| r.0);
    for w in ranges.windows(2) {
        if w[1].0 < w[0].1 {
            return Err(format!(
                "RSAB slot {} overlaps slot {}",
                w[1].2, w[0].2
            ));
        }
    }
    Ok(())
}

/// Encode `SabDescriptor` into the canonical `RSAB` v1 binary payload (8B header + 16B * N).
pub fn encode_rsab_payload(entries: &[SabEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + entries.len() * 16);
    out.extend_from_slice(RSAB_MAGIC);
    out.extend_from_slice(&RSAB_VERSION.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for e in entries {
        out.extend_from_slice(&e.id.to_le_bytes());
        out.extend_from_slice(&e.byte_offset.to_le_bytes());
        out.extend_from_slice(&e.len.to_le_bytes());
        out.push(e.elem_type as u8);
        out.push(e.flags);
        out.extend_from_slice(&e.reserved.to_le_bytes());
    }
    out
}

/// Decode and validate an `RSAB` v1 binary payload.
pub fn decode_rsab_payload(bytes: &[u8], max_bytes: Option<u32>) -> Result<Vec<SabEntry>, String> {
    if bytes.len() < 8 {
        return Err("RSAB payload truncated (< 8 B header)".into());
    }
    if &bytes[0..4] != RSAB_MAGIC {
        return Err("invalid RSAB magic".into());
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != RSAB_VERSION {
        return Err(format!("unsupported RSAB version {version}"));
    }
    let count = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let expected = 8 + count * 16;
    if bytes.len() != expected {
        return Err(format!(
            "RSAB payload length {} != expected {} for {} entries",
            bytes.len(),
            expected,
            count
        ));
    }
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let p = 8 + i * 16;
        entries.push(SabEntry {
            id: u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]),
            byte_offset: u32::from_le_bytes([
                bytes[p + 4],
                bytes[p + 5],
                bytes[p + 6],
                bytes[p + 7],
            ]),
            len: u32::from_le_bytes([bytes[p + 8], bytes[p + 9], bytes[p + 10], bytes[p + 11]]),
            elem_type: SabElemType::from_tag(bytes[p + 12])?,
            flags: bytes[p + 13],
            reserved: u16::from_le_bytes([bytes[p + 14], bytes[p + 15]]),
        });
    }
    validate_entries(&entries, max_bytes)?;
    Ok(entries)
}

/// Remove any existing `"rattle_sab_layout"` custom sections from a valid WASM binary.
pub fn strip_sab_custom_sections(wasm: &[u8]) -> Result<Vec<u8>, String> {
    if wasm.len() < 8 || &wasm[0..8] != b"\x00asm\x01\x00\x00\x00" {
        return Err("invalid WebAssembly magic/version header".into());
    }
    let mut out = Vec::with_capacity(wasm.len());
    out.extend_from_slice(&wasm[0..8]);
    let mut i = 8usize;
    while i < wasm.len() {
        let sec_start = i;
        let sid = wasm[i];
        i += 1;
        let slen = read_uleb32(wasm, &mut i)? as usize;
        if i + slen > wasm.len() {
            return Err(format!("section {sid} truncated"));
        }
        let payload = &wasm[i..i + slen];
        i += slen;
        if sid == 0 {
            let mut npos = 0usize;
            let is_sab_layout = read_uleb32(payload, &mut npos)
                .ok()
                .and_then(|nlen| payload.get(npos..npos + nlen as usize))
                .map(|nb| nb == SAB_SECTION_NAME.as_bytes())
                .unwrap_or(false);
            if is_sab_layout {
                continue;
            }
        }
        out.extend_from_slice(&wasm[sec_start..i]);
    }
    Ok(out)
}

/// Append (replacing any preexisting) WASM custom section (`id = 0`, name = `"rattle_sab_layout"`).
pub fn append_sab_custom_section(wasm: &[u8], entries: &[SabEntry]) -> Result<Vec<u8>, String> {
    let base = strip_sab_custom_sections(wasm)?;
    let name_bytes = SAB_SECTION_NAME.as_bytes();
    let payload = encode_rsab_payload(entries);

    let mut sec_body = Vec::with_capacity(name_bytes.len() + 5 + payload.len());
    write_uleb32(name_bytes.len() as u32, &mut sec_body);
    sec_body.extend_from_slice(name_bytes);
    sec_body.extend_from_slice(&payload);

    let mut out = Vec::with_capacity(base.len() + sec_body.len() + 6);
    out.extend_from_slice(&base);
    out.push(0); // custom section id
    write_uleb32(sec_body.len() as u32, &mut out);
    out.extend_from_slice(&sec_body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsab_v1_pack_validate_and_roundtrip() {
        let manifest = r#"
            1 flag u8 1
            2 stats f32 12
            3 doorbell i32 1 atomic
            4 hi_f64 f64 2
        "#;
        let decls = parse_manifest(manifest).unwrap();
        let desc = pack_slots(&decls).unwrap();
        assert_eq!(desc.entries.len(), 4);
        assert_eq!(desc.total_bytes, 72);
        let bytes = encode_rsab_payload(&desc.entries);
        assert_eq!(bytes.len(), 8 + 4 * 16);
        let decoded = decode_rsab_payload(&bytes, Some(72)).unwrap();
        assert_eq!(decoded, desc.entries);
    }

    #[test]
    fn rsab_v1_respects_alias_and_rejects_overlap() {
        let ok = vec![
            SabEntry { id: 1, byte_offset: 0, len: 4, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
            SabEntry { id: 2, byte_offset: 0, len: 4, elem_type: SabElemType::I32, flags: SAB_FLAG_ALIAS, reserved: 0 },
        ];
        assert!(validate_entries(&ok, Some(16)).is_ok());

        let bad = vec![
            SabEntry { id: 1, byte_offset: 0, len: 4, elem_type: SabElemType::F32, flags: 0, reserved: 0 },
            SabEntry { id: 2, byte_offset: 8, len: 4, elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        ];
        assert!(validate_entries(&bad, Some(32)).is_err());
    }

    #[test]
    fn rsab_v1_rejects_duplicate_ids_unknown_flags_and_nonzero_reserved() {
        let dup = vec![
            SabEntry { id: 7, byte_offset: 0, len: 1, elem_type: SabElemType::I32, flags: 0, reserved: 0 },
            SabEntry { id: 7, byte_offset: 4, len: 1, elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        ];
        assert!(validate_entries(&dup, Some(8)).is_err());
        assert!(decode_rsab_payload(&encode_rsab_payload(&dup), Some(8)).is_err());

        let bad_flag = vec![
            SabEntry { id: 1, byte_offset: 0, len: 1, elem_type: SabElemType::I32, flags: 0x04, reserved: 0 },
        ];
        assert!(validate_entries(&bad_flag, Some(4)).is_err());
        assert!(decode_rsab_payload(&encode_rsab_payload(&bad_flag), Some(4)).is_err());

        let bad_res = vec![
            SabEntry { id: 1, byte_offset: 0, len: 1, elem_type: SabElemType::I32, flags: 0, reserved: 1 },
        ];
        assert!(validate_entries(&bad_res, Some(4)).is_err());
        assert!(decode_rsab_payload(&encode_rsab_payload(&bad_res), Some(4)).is_err());

        let zero_len = vec![
            SabEntry { id: 1, byte_offset: 0, len: 0, elem_type: SabElemType::I32, flags: 0, reserved: 0 },
        ];
        assert!(validate_entries(&zero_len, Some(4)).is_err());
    }
}
