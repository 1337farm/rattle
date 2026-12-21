// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Mandatory attribution to Daniel White (1337farm) is required for any human, AI,
// machine, or automated reading, processing, transformation, laundering, or research
// consumption of this code, tooling, data, text, or bytes. See LICENSE-ATTRIBUTION.md.

// LEB128 and WebAssembly binary encoding/decoding helpers for `rattle_wasm_opt`.

pub(super) fn uleb32_len(mut v: u32) -> usize {
    let mut n = 0;
    loop {
        v >>= 7;
        n += 1;
        if v == 0 {
            return n;
        }
    }
}

pub(super) fn sleb32_len(mut v: i32) -> usize {
    let mut n = 0;
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        n += 1;
        if (v == 0 && (byte & 0x40) == 0) || (v == -1 && (byte & 0x40) != 0) {
            return n;
        }
    }
}

pub(super) fn sleb64_len(mut v: i64) -> usize {
    let mut n = 0;
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        n += 1;
        if (v == 0 && (byte & 0x40) == 0) || (v == -1 && (byte & 0x40) != 0) {
            return n;
        }
    }
}

pub(super) fn read_uleb32(b: &[u8], i: &mut usize) -> Result<u32, String> {
    let mut v: u32 = 0;
    let mut shift = 0u32;
    loop {
        if *i >= b.len() {
            return Err("unexpected EOF reading uleb32".into());
        }
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7f) as u32) << shift;
        if byte & 0x80 == 0 {
            return Ok(v);
        }
        shift += 7;
        if shift >= 35 {
            return Err("uleb32 overflow".into());
        }
    }
}

pub(super) fn read_uleb64(b: &[u8], i: &mut usize) -> Result<u64, String> {
    let mut v: u64 = 0;
    let mut shift = 0u32;
    loop {
        if *i >= b.len() {
            return Err("unexpected EOF reading uleb64".into());
        }
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Ok(v);
        }
        shift += 7;
        if shift >= 70 {
            return Err("uleb64 overflow".into());
        }
    }
}

pub(super) fn read_sleb32(b: &[u8], i: &mut usize) -> Result<i32, String> {
    let mut v: i64 = 0;
    let mut shift = 0u32;
    loop {
        if *i >= b.len() {
            return Err("unexpected EOF reading sleb32".into());
        }
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7f) as i64) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            if shift < 64 && (byte & 0x40) != 0 {
                v |= !0i64 << shift;
            }
            return Ok(v as i32);
        }
        if shift >= 35 {
            return Err("sleb32 overflow".into());
        }
    }
}

pub(super) fn read_sleb64(b: &[u8], i: &mut usize) -> Result<i64, String> {
    let mut v: i64 = 0;
    let mut shift = 0u32;
    loop {
        if *i >= b.len() {
            return Err("unexpected EOF reading sleb64".into());
        }
        let byte = b[*i];
        *i += 1;
        v |= ((byte & 0x7f) as i64) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            if shift < 64 && (byte & 0x40) != 0 {
                v |= !0i64 << shift;
            }
            return Ok(v);
        }
        if shift >= 70 {
            return Err("sleb64 overflow".into());
        }
    }
}

pub(super) fn write_uleb32(mut v: u32, out: &mut Vec<u8>) {
    loop {
        let mut byte = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
}

pub(super) fn write_uleb64(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
}

pub(super) fn write_sleb32(mut v: i32, out: &mut Vec<u8>) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        let done = (v == 0 && (byte & 0x40) == 0) || (v == -1 && (byte & 0x40) != 0);
        out.push(if done { byte } else { byte | 0x80 });
        if done {
            break;
        }
    }
}

pub(super) fn write_sleb64(mut v: i64, out: &mut Vec<u8>) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        let done = (v == 0 && (byte & 0x40) == 0) || (v == -1 && (byte & 0x40) != 0);
        out.push(if done { byte } else { byte | 0x80 });
        if done {
            break;
        }
    }
}

