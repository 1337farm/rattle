//! Zero-copy `#![no_std]` `.safetensors` parser for `omr-wasm`.
//!
//! Validates 8-byte little-endian `header_len`, scans JSON metadata without heap
//! allocation, enforces bounds + overflow checks, and verifies 16-byte SIMD128
//! alignment for `I8` weight tensors (4-byte alignment for `F32` scales).

use crate::arena::SIMD_ALIGN;

pub const MAX_RANK: usize = 4;
pub const MAX_HEADER_BYTES: usize = 524_288;
const MAX_JSON_DEPTH: usize = 8;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DType {
    I8 = 0,
    F32 = 1,
    U64 = 2,
}

impl DType {
    #[inline]
    pub const fn elem_bytes(self) -> usize {
        match self {
            DType::I8 => 1,
            DType::F32 => 4,
            DType::U64 => 8,
        }
    }

    #[inline]
    pub const fn required_align(self) -> usize {
        match self {
            DType::I8 => SIMD_ALIGN,
            DType::F32 => 4,
            DType::U64 => SIMD_ALIGN,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorView<'a> {
    pub dtype: DType,
    pub rank: u8,
    pub shape: [usize; MAX_RANK],
    pub data_offset: usize, // offset relative to start of file buffer
    pub bytes: &'a [u8],
}

impl<'a> TensorView<'a> {
    #[inline]
    pub fn as_i8(&self) -> Result<&'a [i8], SafetensorsError> {
        if self.dtype != DType::I8 {
            return Err(SafetensorsError::UnsupportedDType);
        }
        Ok(crate::slice_cast::bytes_as_i8(self.bytes))
    }

    #[inline]
    pub fn read_f32(&self, idx: usize) -> Result<f32, SafetensorsError> {
        if self.dtype != DType::F32 {
            return Err(SafetensorsError::UnsupportedDType);
        }
        let off = idx.checked_mul(4).ok_or(SafetensorsError::InvalidOffset)?;
        let end = off.checked_add(4).ok_or(SafetensorsError::InvalidOffset)?;
        if end > self.bytes.len() {
            return Err(SafetensorsError::InvalidOffset);
        }
        let arr = [
            self.bytes[off],
            self.bytes[off + 1],
            self.bytes[off + 2],
            self.bytes[off + 3],
        ];
        Ok(f32::from_le_bytes(arr))
    }

    #[inline]
    pub fn as_u64(&self) -> Result<&'a [u64], SafetensorsError> {
        if self.dtype != DType::U64 {
            return Err(SafetensorsError::UnsupportedDType);
        }
        crate::slice_cast::bytes_as_u64(self.bytes).ok_or(SafetensorsError::UnalignedTensor)
    }

    #[inline]
    pub fn read_u64(&self, idx: usize) -> Result<u64, SafetensorsError> {
        if self.dtype != DType::U64 {
            return Err(SafetensorsError::UnsupportedDType);
        }
        let off = idx.checked_mul(8).ok_or(SafetensorsError::InvalidOffset)?;
        let end = off.checked_add(8).ok_or(SafetensorsError::InvalidOffset)?;
        if end > self.bytes.len() {
            return Err(SafetensorsError::InvalidOffset);
        }
        let arr = [
            self.bytes[off],
            self.bytes[off + 1],
            self.bytes[off + 2],
            self.bytes[off + 3],
            self.bytes[off + 4],
            self.bytes[off + 5],
            self.bytes[off + 6],
            self.bytes[off + 7],
        ];
        Ok(u64::from_le_bytes(arr))
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafetensorsError {
    BufferTooShort = -1,
    InvalidHeaderLen = -2,
    MalformedJson = -3,
    TensorNotFound = -4,
    UnsupportedDType = -5,
    InvalidRank = -6,
    ShapeOverflow = -7,
    InvalidOffset = -8,
    ByteSizeMismatch = -9,
    UnalignedTensor = -10,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OmrTensorMeta {
    pub dtype: u8,
    pub rank: u8,
    pub _pad: [u8; 6],
    pub shape: [u32; MAX_RANK],
    pub data_offset: u64,
    pub data_len: u64,
}

struct Cursor<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    #[inline]
    fn new(b: &'a [u8]) -> Self {
        Self { b, pos: 0 }
    }

    #[inline]
    fn skip_ws(&mut self) {
        while self.pos < self.b.len() {
            match self.b[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    #[inline]
    fn expect_byte(&mut self, expected: u8) -> Result<(), SafetensorsError> {
        self.skip_ws();
        if self.peek() == Some(expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(SafetensorsError::MalformedJson)
        }
    }

    fn parse_string(&mut self) -> Result<&'a [u8], SafetensorsError> {
        self.skip_ws();
        if self.peek() != Some(b'"') {
            return Err(SafetensorsError::MalformedJson);
        }
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.b.len() {
            let ch = self.b[self.pos];
            if ch == b'"' {
                let slice = &self.b[start..self.pos];
                self.pos += 1;
                return Ok(slice);
            }
            if ch == b'\\' {
                self.pos += 1;
                if self.pos >= self.b.len() {
                    return Err(SafetensorsError::MalformedJson);
                }
                self.pos += 1;
                continue;
            }
            if ch < 0x20 {
                return Err(SafetensorsError::MalformedJson);
            }
            self.pos += 1;
        }
        Err(SafetensorsError::MalformedJson)
    }

    fn parse_usize(&mut self) -> Result<usize, SafetensorsError> {
        self.skip_ws();
        let start = self.pos;
        let mut val: usize = 0;
        while self.pos < self.b.len() {
            let ch = self.b[self.pos];
            if ch.is_ascii_digit() {
                val = val
                    .checked_mul(10)
                    .and_then(|v| v.checked_add((ch - b'0') as usize))
                    .ok_or(SafetensorsError::ShapeOverflow)?;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(SafetensorsError::MalformedJson);
        }
        Ok(val)
    }

    fn skip_value(&mut self, _depth: usize) -> Result<(), SafetensorsError> {
        // Explicit fixed-capacity stack (zero recursion -> BuildOp RUST_DIRECT_RECURSION = 0):
        //   0 = expect any JSON value
        //   1 = after object value (expect ',' + key + ':' + value OR '}')
        //   2 = after array value (expect ',' + value OR ']')
        let mut stack = [0u8; MAX_JSON_DEPTH + 1];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let state = stack[sp];
            self.skip_ws();
            match state {
                0 => match self.peek() {
                    Some(b'"') => {
                        let _ = self.parse_string()?;
                    }
                    Some(b'{') => {
                        self.pos += 1;
                        self.skip_ws();
                        if self.peek() == Some(b'}') {
                            self.pos += 1;
                        } else {
                            if sp + 2 > stack.len() {
                                return Err(SafetensorsError::MalformedJson);
                            }
                            let _ = self.parse_string()?;
                            self.expect_byte(b':')?;
                            stack[sp] = 1;
                            stack[sp + 1] = 0;
                            sp += 2;
                        }
                    }
                    Some(b'[') => {
                        self.pos += 1;
                        self.skip_ws();
                        if self.peek() == Some(b']') {
                            self.pos += 1;
                        } else {
                            if sp + 2 > stack.len() {
                                return Err(SafetensorsError::MalformedJson);
                            }
                            stack[sp] = 2;
                            stack[sp + 1] = 0;
                            sp += 2;
                        }
                    }
                    Some(b't') if self.b[self.pos..].starts_with(b"true") => {
                        self.pos += 4;
                    }
                    Some(b'f') if self.b[self.pos..].starts_with(b"false") => {
                        self.pos += 5;
                    }
                    Some(b'n') if self.b[self.pos..].starts_with(b"null") => {
                        self.pos += 4;
                    }
                    Some(ch) if ch == b'-' || ch.is_ascii_digit() => {
                        if ch == b'-' {
                            self.pos += 1;
                        }
                        let start = self.pos;
                        while self.pos < self.b.len() {
                            match self.b[self.pos] {
                                b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-' => self.pos += 1,
                                _ => break,
                            }
                        }
                        if self.pos == start {
                            return Err(SafetensorsError::MalformedJson);
                        }
                    }
                    _ => return Err(SafetensorsError::MalformedJson),
                },
                1 => match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                        if sp + 2 > stack.len() {
                            return Err(SafetensorsError::MalformedJson);
                        }
                        let _ = self.parse_string()?;
                        self.expect_byte(b':')?;
                        stack[sp] = 1;
                        stack[sp + 1] = 0;
                        sp += 2;
                    }
                    Some(b'}') => {
                        self.pos += 1;
                    }
                    _ => return Err(SafetensorsError::MalformedJson),
                },
                2 => match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                        if sp + 2 > stack.len() {
                            return Err(SafetensorsError::MalformedJson);
                        }
                        stack[sp] = 2;
                        stack[sp + 1] = 0;
                        sp += 2;
                    }
                    Some(b']') => {
                        self.pos += 1;
                    }
                    _ => return Err(SafetensorsError::MalformedJson),
                },
                _ => return Err(SafetensorsError::MalformedJson),
            }
        }
        Ok(())
    }

    fn parse_tensor_entry(&mut self) -> Result<(DType, u8, [usize; MAX_RANK], usize, usize), SafetensorsError> {
        self.expect_byte(b'{')?;
        let mut dtype: Option<DType> = None;
        let mut rank: u8 = 0;
        let mut shape = [0usize; MAX_RANK];
        let mut seen_shape = false;
        let mut offsets: Option<(usize, usize)> = None;

        self.skip_ws();
        if self.peek() == Some(b'}') {
            return Err(SafetensorsError::MalformedJson);
        }
        loop {
            let key = self.parse_string()?;
            self.expect_byte(b':')?;
            if key == b"dtype" {
                if dtype.is_some() {
                    return Err(SafetensorsError::MalformedJson);
                }
                let val = self.parse_string()?;
                dtype = match val {
                    b"I8" => Some(DType::I8),
                    b"F32" => Some(DType::F32),
                    b"U64" => Some(DType::U64),
                    _ => return Err(SafetensorsError::UnsupportedDType),
                };
            } else if key == b"shape" {
                if seen_shape {
                    return Err(SafetensorsError::MalformedJson);
                }
                self.expect_byte(b'[')?;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    return Err(SafetensorsError::InvalidRank);
                }
                let mut r = 0usize;
                loop {
                    if r >= MAX_RANK {
                        return Err(SafetensorsError::InvalidRank);
                    }
                    shape[r] = self.parse_usize()?;
                    r += 1;
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return Err(SafetensorsError::MalformedJson),
                    }
                }
                rank = r as u8;
                seen_shape = true;
            } else if key == b"data_offsets" {
                if offsets.is_some() {
                    return Err(SafetensorsError::MalformedJson);
                }
                self.expect_byte(b'[')?;
                let start = self.parse_usize()?;
                self.expect_byte(b',')?;
                let end = self.parse_usize()?;
                self.expect_byte(b']')?;
                offsets = Some((start, end));
            } else {
                self.skip_value(1)?;
            }

            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(SafetensorsError::MalformedJson),
            }
        }

        let dt = dtype.ok_or(SafetensorsError::MalformedJson)?;
        if !seen_shape || rank == 0 {
            return Err(SafetensorsError::InvalidRank);
        }
        let (start, end) = offsets.ok_or(SafetensorsError::MalformedJson)?;
        Ok((dt, rank, shape, start, end))
    }
}

/// Zero-copy lookup of tensor `name` inside a `.safetensors` byte buffer.
pub fn lookup_tensor<'a>(buf: &'a [u8], name: &str) -> Result<TensorView<'a>, SafetensorsError> {
    if buf.len() < 8 {
        return Err(SafetensorsError::BufferTooShort);
    }
    let header_len_u64 = u64::from_le_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ]);
    let header_len = usize::try_from(header_len_u64).map_err(|_| SafetensorsError::InvalidHeaderLen)?;
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return Err(SafetensorsError::InvalidHeaderLen);
    }
    let data_base = 8usize
        .checked_add(header_len)
        .ok_or(SafetensorsError::InvalidHeaderLen)?;
    if data_base > buf.len() {
        return Err(SafetensorsError::InvalidHeaderLen);
    }

    let header = &buf[8..data_base];
    let data = &buf[data_base..];
    let target = name.as_bytes();

    let mut cur = Cursor::new(header);
    cur.expect_byte(b'{')?;
    cur.skip_ws();
    if cur.peek() == Some(b'}') {
        return Err(SafetensorsError::TensorNotFound);
    }

    loop {
        let key = cur.parse_string()?;
        cur.expect_byte(b':')?;
        if key == b"__metadata__" || key != target {
            cur.skip_value(1)?;
        } else {
            let (dtype, rank, shape, start, end) = cur.parse_tensor_entry()?;
            if end < start || end > data.len() {
                return Err(SafetensorsError::InvalidOffset);
            }
            let mut elems: usize = 1;
            for i in 0..(rank as usize) {
                elems = elems
                    .checked_mul(shape[i])
                    .ok_or(SafetensorsError::ShapeOverflow)?;
            }
            let expected_bytes = elems
                .checked_mul(dtype.elem_bytes())
                .ok_or(SafetensorsError::ShapeOverflow)?;
            if end - start != expected_bytes {
                return Err(SafetensorsError::ByteSizeMismatch);
            }
            let file_off = data_base
                .checked_add(start)
                .ok_or(SafetensorsError::InvalidOffset)?;
            let req_align = dtype.required_align();
            if file_off % req_align != 0 {
                return Err(SafetensorsError::UnalignedTensor);
            }
            return Ok(TensorView {
                dtype,
                rank,
                shape,
                data_offset: file_off,
                bytes: &data[start..end],
            });
        }

        cur.skip_ws();
        match cur.peek() {
            Some(b',') => cur.pos += 1,
            Some(b'}') => break,
            _ => return Err(SafetensorsError::MalformedJson),
        }
    }

    Err(SafetensorsError::TensorNotFound)
}


/// Zero-copy lookup of a string value inside the top-level `"__metadata__"` object.
pub fn metadata_str<'a>(buf: &'a [u8], key: &[u8]) -> Result<Option<&'a str>, SafetensorsError> {
    if buf.len() < 8 {
        return Err(SafetensorsError::BufferTooShort);
    }
    let header_len_u64 = u64::from_le_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ]);
    let header_len = usize::try_from(header_len_u64).map_err(|_| SafetensorsError::InvalidHeaderLen)?;
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return Err(SafetensorsError::InvalidHeaderLen);
    }
    let data_base = 8usize
        .checked_add(header_len)
        .ok_or(SafetensorsError::InvalidHeaderLen)?;
    if data_base > buf.len() {
        return Err(SafetensorsError::InvalidHeaderLen);
    }
    let header = &buf[8..data_base];
    let mut cur = Cursor::new(header);
    cur.expect_byte(b'{')?;
    cur.skip_ws();
    if cur.peek() == Some(b'}') {
        return Ok(None);
    }
    loop {
        let top_key = cur.parse_string()?;
        cur.expect_byte(b':')?;
        if top_key != b"__metadata__" {
            cur.skip_value(1)?;
        } else {
            cur.expect_byte(b'{')?;
            cur.skip_ws();
            if cur.peek() == Some(b'}') {
                return Ok(None);
            }
            loop {
                let mk = cur.parse_string()?;
                cur.expect_byte(b':')?;
                if mk == key {
                    let mv = cur.parse_string()?;
                    let s = core::str::from_utf8(mv).map_err(|_| SafetensorsError::MalformedJson)?;
                    return Ok(Some(s));
                } else {
                    cur.skip_value(1)?;
                }
                cur.skip_ws();
                match cur.peek() {
                    Some(b',') => cur.pos += 1,
                    Some(b'}') => return Ok(None),
                    _ => return Err(SafetensorsError::MalformedJson),
                }
            }
        }
        cur.skip_ws();
        match cur.peek() {
            Some(b',') => cur.pos += 1,
            Some(b'}') => break,
            _ => return Err(SafetensorsError::MalformedJson),
        }
    }
    Ok(None)
}

const _: () = assert!(core::mem::size_of::<OmrTensorMeta>() == 40);
const _: () = assert!(core::mem::align_of::<OmrTensorMeta>() == 8);
